// [LAYER: INFRASTRUCTURE]
//! R2-backed live Messenger chat store with real-time broadcast pub/sub.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::domain::types::{
    normalize_chat_thread_status, sanitize_chat_csat_comment, sanitize_chat_email,
    sanitize_chat_sender_name, sanitize_chat_source_page, sanitize_chat_tags, sanitize_chat_topic,
    sanitize_chat_visited_pages, validate_chat_body, ChatSenderRole, CmsAppRecord, CmsChatMessage,
    CmsChatThread, FabricError, PostChatMessageInput, PostChatOutcome,
};
use crate::infrastructure::cms_coherence::CoherenceCoordinator;
use crate::plumbing::crypto::{constant_time_eq, sha256_hex};
use crate::plumbing::sync::SharedState;
use crate::storage::R2ObjectStore;

const MAX_MESSAGES_PER_THREAD: usize = 200;
const MAX_THREADS_PER_SITE: usize = 200;

#[derive(Clone)]
pub(crate) struct CmsChatStore {
    r2: R2ObjectStore,
    coordinator: Option<CoherenceCoordinator>,
    threads_cache: SharedState<HashMap<String, Vec<CmsChatThread>>>,
    messages_cache: SharedState<HashMap<String, Vec<CmsChatMessage>>>,
    presence: SharedState<HashMap<String, (bool, DateTime<Utc>)>>,
    site_locks: SharedState<HashMap<String, Arc<Mutex<()>>>>,
}

impl CmsChatStore {
    pub(crate) fn with_coordinator(
        r2: R2ObjectStore,
        coordinator: Option<CoherenceCoordinator>,
    ) -> Self {
        Self {
            r2,
            coordinator,
            threads_cache: SharedState::default(),
            messages_cache: SharedState::default(),
            presence: SharedState::default(),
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

    fn threads_r2_key(slug: &str) -> String {
        format!("cms/chat/{slug}/threads.json")
    }

    fn messages_r2_key(slug: &str, thread_id: &str) -> String {
        format!("cms/chat/{slug}/threads/{thread_id}.json")
    }

    fn presence_map_key(tenant_id: &str, app_id: &str) -> String {
        format!("{tenant_id}:{app_id}")
    }

    fn presence_r2_key(tenant_id: &str, app_id: &str) -> String {
        format!("cms/chat/presence/{tenant_id}/{app_id}.json")
    }

    fn presence_coord_key(tenant_id: &str, app_id: &str) -> String {
        format!("galxai:cms_chat:presence:{tenant_id}:{app_id}")
    }

    fn load_threads(&self, slug: &str) -> Result<Vec<CmsChatThread>, FabricError> {
        let coord_key = format!("galxai:cms_chat:threads:{slug}");
        if let Some(ref coord) = self.coordinator {
            if let Some(bytes) = coord.get_bytes_sync(&coord_key)? {
                let parsed = serde_json::from_slice::<Vec<CmsChatThread>>(&bytes).map_err(|e| {
                    FabricError::Internal(format!(
                        "corrupt CMS chat threads coordinator state for '{slug}': {e}"
                    ))
                })?;
                self.threads_cache
                    .write()
                    .insert(slug.to_string(), parsed.clone());
                return Ok(parsed);
            }
        }
        if self.r2.has_cloudflare() || !self.threads_cache.read().contains_key(slug) {
            match self.r2.get_bytes_fresh(&Self::threads_r2_key(slug)) {
                Ok(bytes) => {
                    let parsed =
                        serde_json::from_slice::<Vec<CmsChatThread>>(&bytes).map_err(|e| {
                            FabricError::Internal(format!(
                                "corrupt CMS chat threads R2 state for '{slug}': {e}"
                            ))
                        })?;
                    self.threads_cache
                        .write()
                        .insert(slug.to_string(), parsed.clone());
                    return Ok(parsed);
                }
                Err(FabricError::ArtifactNotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(self
            .threads_cache
            .read()
            .get(slug)
            .cloned()
            .unwrap_or_default())
    }

    fn persist_threads(&self, slug: &str, threads: &[CmsChatThread]) -> Result<(), FabricError> {
        let json_bytes = serde_json::to_vec(threads)
            .map_err(|e| FabricError::BadRequest(format!("chat threads serialization: {e}")))?;
        if let Some(ref coord) = self.coordinator {
            coord.set_bytes_sync(
                &format!("galxai:cms_chat:threads:{slug}"),
                &json_bytes,
                "galxai:cms_chat:invalidate",
                slug.as_bytes(),
            )?;
        }
        self.r2
            .put_bytes_coherent(&Self::threads_r2_key(slug), json_bytes)?;
        self.threads_cache
            .write()
            .insert(slug.to_string(), threads.to_vec());
        Ok(())
    }

    fn load_messages(
        &self,
        slug: &str,
        thread_id: &str,
    ) -> Result<Vec<CmsChatMessage>, FabricError> {
        let cache_key = format!("{slug}:{thread_id}");
        let coord_key = format!("galxai:cms_chat:msgs:{slug}:{thread_id}");
        if let Some(ref coord) = self.coordinator {
            if let Some(bytes) = coord.get_bytes_sync(&coord_key)? {
                let parsed =
                    serde_json::from_slice::<Vec<CmsChatMessage>>(&bytes).map_err(|e| {
                        FabricError::Internal(format!(
                        "corrupt CMS chat messages coordinator state for '{slug}/{thread_id}': {e}"
                    ))
                    })?;
                self.messages_cache
                    .write()
                    .insert(cache_key, parsed.clone());
                return Ok(parsed);
            }
        }
        if self.r2.has_cloudflare() || !self.messages_cache.read().contains_key(&cache_key) {
            match self
                .r2
                .get_bytes_fresh(&Self::messages_r2_key(slug, thread_id))
            {
                Ok(bytes) => {
                    let parsed =
                        serde_json::from_slice::<Vec<CmsChatMessage>>(&bytes).map_err(|e| {
                            FabricError::Internal(format!(
                                "corrupt CMS chat messages R2 state for '{slug}/{thread_id}': {e}"
                            ))
                        })?;
                    self.messages_cache
                        .write()
                        .insert(cache_key, parsed.clone());
                    return Ok(parsed);
                }
                Err(FabricError::ArtifactNotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(self
            .messages_cache
            .read()
            .get(&cache_key)
            .cloned()
            .unwrap_or_default())
    }

    fn persist_messages(
        &self,
        slug: &str,
        thread_id: &str,
        messages: &[CmsChatMessage],
    ) -> Result<(), FabricError> {
        let json_bytes = serde_json::to_vec(messages)
            .map_err(|e| FabricError::BadRequest(format!("chat messages serialization: {e}")))?;
        if let Some(ref coord) = self.coordinator {
            coord.set_bytes_sync(
                &format!("galxai:cms_chat:msgs:{slug}:{thread_id}"),
                &json_bytes,
                "galxai:cms_chat:invalidate",
                format!("{slug}:{thread_id}").as_bytes(),
            )?;
        }
        self.r2
            .put_bytes_coherent(&Self::messages_r2_key(slug, thread_id), json_bytes)?;
        self.messages_cache
            .write()
            .insert(format!("{slug}:{thread_id}"), messages.to_vec());
        Ok(())
    }

    fn hash_secret(slug: &str, secret: &str) -> String {
        sha256_hex(format!("{slug}:{}", secret.trim()).as_bytes())
    }

    fn lock_site_chat(
        &self,
        slug: &str,
    ) -> Result<crate::infrastructure::cms_coherence::DistributedLeaseGuard, FabricError> {
        CoherenceCoordinator::acquire_distributed_lock(
            self.coordinator.as_ref(),
            &self.r2,
            &format!("galxai:cms_chat:lock:{slug}"),
            &format!("cms/chat/{slug}/site.lease.json"),
            &format!("cms/chat/{slug}/site.lock"),
            5_000,
        )
    }

    fn thread_belongs_to_app(thread: &CmsChatThread, app: &CmsAppRecord) -> bool {
        thread.app_id == app.app_id
            && thread
                .tenant_id
                .as_deref()
                .is_none_or(|tid| tid == app.tenant_id)
    }

    fn authorize_thread_access(
        app: &CmsAppRecord,
        thread: &CmsChatThread,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<(), FabricError> {
        if !Self::thread_belongs_to_app(thread, app) {
            return Err(FabricError::ArtifactNotFound(format!(
                "chat thread '{}'",
                thread.thread_id
            )));
        }
        if owner_tenant_id.is_some_and(|t| t == app.tenant_id) {
            return Ok(());
        }
        let provided = visitor_secret
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(FabricError::Unauthorized)?;
        if constant_time_eq(
            Self::hash_secret(&thread.slug, provided).as_bytes(),
            thread.visitor_token_hash.as_bytes(),
        ) {
            Ok(())
        } else {
            Err(FabricError::Unauthorized)
        }
    }

    fn evict_excess_threads(&self, slug: &str, threads: &mut Vec<CmsChatThread>) {
        if threads.len() <= MAX_THREADS_PER_SITE {
            return;
        }
        // Preserve open threads before resolved ones when trimming historical overflow.
        threads.sort_by(|a, b| {
            let a_open = a.status != "resolved";
            let b_open = b.status != "resolved";
            b_open
                .cmp(&a_open)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
        let removed: Vec<CmsChatThread> = threads.drain(MAX_THREADS_PER_SITE..).collect();
        if !removed.is_empty() {
            let mut cache = self.messages_cache.write();
            for old in removed {
                cache.remove(&format!("{slug}:{}", old.thread_id));
                let _ = self
                    .r2
                    .delete_bytes(&Self::messages_r2_key(slug, &old.thread_id));
                if let Some(ref coord) = self.coordinator {
                    let coord_key = format!("galxai:cms_chat:msgs:{slug}:{}", old.thread_id);
                    let payload = format!("{slug}:{}", old.thread_id);
                    let _ = coord.del_and_publish_sync(
                        &[coord_key.as_str()],
                        "galxai:cms_chat:invalidate",
                        payload.as_bytes(),
                    );
                }
            }
        }
        threads.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    }

    pub(crate) fn post_message(
        &self,
        app: &CmsAppRecord,
        input: PostChatMessageInput<'_>,
    ) -> Result<PostChatOutcome, FabricError> {
        let slug = input.slug;
        let clean_body = validate_chat_body(input.body)?;
        let is_owner = input.owner_tenant_id == Some(app.tenant_id.as_str());
        if (input.sender_role == ChatSenderRole::Owner || input.is_internal) && !is_owner {
            return Err(FabricError::Unauthorized);
        }

        let mtx = self.site_lock(slug);
        let _guard = mtx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _peer = self.lock_site_chat(slug)?;
        let now = Utc::now();
        let mut threads = self.load_threads(slug)?;
        let is_new_thread = input
            .thread_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none();

        let target_idx = match input.thread_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(tid) => {
                let idx = threads
                    .iter()
                    .position(|t| t.thread_id == tid && Self::thread_belongs_to_app(t, app))
                    .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{tid}'")))?;
                Self::authorize_thread_access(
                    app,
                    &threads[idx],
                    input.visitor_secret,
                    input.owner_tenant_id,
                )?;
                idx
            }
            None => {
                if input.sender_role == ChatSenderRole::Owner {
                    return Err(FabricError::BadRequest(
                        "owner reply requires an existing thread_id".to_string(),
                    ));
                }
                let secret = input
                    .visitor_secret
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or(FabricError::Unauthorized)?;
                if secret.len() < 16 {
                    return Err(FabricError::BadRequest(
                        "visitor_token must be at least 16 characters".to_string(),
                    ));
                }
                let visitor_name = sanitize_chat_sender_name(input.sender_name, "Site Visitor");
                let mut visited_pages = sanitize_chat_visited_pages(input.visited_pages);
                if let Some(src) = sanitize_chat_source_page(input.source_page) {
                    if !visited_pages.contains(&src) {
                        visited_pages.push(src);
                    }
                }
                let new_thread = CmsChatThread {
                    thread_id: format!("thr_{}", Uuid::new_v4().simple()),
                    tenant_id: Some(app.tenant_id.clone()),
                    app_id: app.app_id.clone(),
                    slug: slug.to_string(),
                    visitor_name,
                    visitor_email: sanitize_chat_email(input.visitor_email),
                    visitor_locale: input
                        .visitor_locale
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| crate::domain::cms::normalize_cms_locale(Some(s)).to_string()),
                    source_page: sanitize_chat_source_page(input.source_page),
                    topic: sanitize_chat_topic(input.topic),
                    visited_pages,
                    tags: Vec::new(),
                    status: "open".to_string(),
                    visitor_token_hash: Self::hash_secret(slug, secret),
                    last_message_preview: String::new(),
                    unread_owner_count: 0,
                    unread_visitor_count: 0,
                    csat_rating: None,
                    csat_comment: None,
                    created_at: now,
                    updated_at: now,
                };
                let new_tid = new_thread.thread_id.clone();
                threads.insert(0, new_thread);
                self.evict_excess_threads(slug, &mut threads);
                threads
                    .iter()
                    .position(|t| t.thread_id == new_tid)
                    .unwrap_or(0)
            }
        };

        let resolved_sender_name = match input.sender_role {
            ChatSenderRole::Visitor => {
                sanitize_chat_sender_name(input.sender_name, &threads[target_idx].visitor_name)
            }
            ChatSenderRole::Owner => sanitize_chat_sender_name(input.sender_name, &app.name),
        };

        let msg = CmsChatMessage {
            id: format!("msg_{}", Uuid::new_v4().simple()),
            thread_id: threads[target_idx].thread_id.clone(),
            sender_role: input.sender_role,
            sender_name: resolved_sender_name,
            body: clean_body.clone(),
            is_internal: input.is_internal,
            created_at: now,
        };

        let mut messages = self.load_messages(slug, &msg.thread_id)?;
        messages.push(msg.clone());

        // When a visitor starts a new conversation while the owner is explicitly set Away,
        // emit a concise automatic receipt confirmation (tawk.to / Tidio offline pattern).
        let auto_reply = if is_new_thread
            && input.sender_role == ChatSenderRole::Visitor
            && self.is_explicitly_away(&app.tenant_id, &app.app_id)
        {
            let email_hint = if threads[target_idx].visitor_email.is_some()
                || sanitize_chat_email(input.visitor_email).is_some()
            {
                "We have your email and will reply shortly."
            } else {
                "Drop your email anytime in the form below so we can follow up."
            };
            let reply_msg = CmsChatMessage {
                id: format!("msg_{}", Uuid::new_v4().simple()),
                thread_id: msg.thread_id.clone(),
                sender_role: ChatSenderRole::Owner,
                sender_name: format!("{} · Auto-Reply", app.name),
                body: format!(
                    "Thanks for messaging {}! We're currently away. {email_hint}",
                    app.name
                ),
                is_internal: false,
                created_at: now + Duration::milliseconds(1),
            };
            messages.push(reply_msg.clone());
            Some(reply_msg)
        } else {
            None
        };

        if messages.len() > MAX_MESSAGES_PER_THREAD {
            let excess = messages.len() - MAX_MESSAGES_PER_THREAD;
            messages.drain(0..excess);
        }
        self.persist_messages(slug, &msg.thread_id, &messages)?;

        let thread = &mut threads[target_idx];
        thread.updated_at = now;
        if let Some(email) = sanitize_chat_email(input.visitor_email) {
            thread.visitor_email = Some(email);
        }
        if let Some(loc) = input
            .visitor_locale
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            thread.visitor_locale =
                Some(crate::domain::cms::normalize_cms_locale(Some(loc)).to_string());
        }
        if let Some(topic) = sanitize_chat_topic(input.topic) {
            thread.topic = Some(topic);
        }
        for page in sanitize_chat_visited_pages(input.visited_pages) {
            if !thread.visited_pages.contains(&page) && thread.visited_pages.len() < 10 {
                thread.visited_pages.push(page);
            }
        }
        if !input.is_internal {
            thread.last_message_preview = clean_body.chars().take(80).collect();
            match input.sender_role {
                ChatSenderRole::Visitor => {
                    thread.status = "open".to_string();
                    thread.unread_owner_count += 1;
                    thread.unread_visitor_count = 0;
                }
                ChatSenderRole::Owner => {
                    thread.unread_visitor_count += 1;
                    thread.unread_owner_count = 0;
                }
            }
        }
        let updated_thread = thread.clone();
        threads.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        self.persist_threads(slug, &threads)?;

        Ok(PostChatOutcome {
            thread: updated_thread,
            message: msg,
            auto_reply,
        })
    }

    pub(crate) fn is_explicitly_away(&self, tenant_id: &str, app_id: &str) -> bool {
        if let Some(ref coord) = self.coordinator {
            if let Ok(Some(bytes)) =
                coord.get_bytes_sync(&Self::presence_coord_key(tenant_id, app_id))
            {
                if let Ok((online, _)) = serde_json::from_slice::<(bool, DateTime<Utc>)>(&bytes) {
                    return !online;
                }
            }
        }
        if self.r2.has_cloudflare() {
            if let Ok(bytes) = self
                .r2
                .get_bytes_fresh(&Self::presence_r2_key(tenant_id, app_id))
            {
                if let Ok((online, _)) = serde_json::from_slice::<(bool, DateTime<Utc>)>(&bytes) {
                    return !online;
                }
            }
        }
        self.presence
            .read()
            .get(&Self::presence_map_key(tenant_id, app_id))
            .is_some_and(|(online, _)| !*online)
    }

    pub(crate) fn get_thread(
        &self,
        app: &CmsAppRecord,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<(CmsChatThread, Vec<CmsChatMessage>), FabricError> {
        let threads = self.load_threads(slug)?;
        let thread = threads
            .into_iter()
            .find(|t| t.thread_id == thread_id && Self::thread_belongs_to_app(t, app))
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{thread_id}'")))?;
        Self::authorize_thread_access(app, &thread, visitor_secret, owner_tenant_id)?;
        let is_owner = owner_tenant_id.is_some_and(|t| t == app.tenant_id);
        let mut messages = self.load_messages(slug, thread_id)?;
        if !is_owner {
            // Never expose owner-only private whisper notes to visitors.
            messages.retain(|m| !m.is_internal);
        }
        Ok((thread, messages))
    }

    pub(crate) fn list_owner_threads(
        &self,
        app: &CmsAppRecord,
        slug: &str,
    ) -> Result<Vec<CmsChatThread>, FabricError> {
        let mut threads = self.load_threads(slug)?;
        threads.retain(|t| Self::thread_belongs_to_app(t, app));
        threads.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(threads)
    }

    pub(crate) fn set_thread_status(
        &self,
        app: &CmsAppRecord,
        slug: &str,
        thread_id: &str,
        status: &str,
    ) -> Result<CmsChatThread, FabricError> {
        let clean_status = normalize_chat_thread_status(status)?;
        let mtx = self.site_lock(slug);
        let _guard = mtx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _peer = self.lock_site_chat(slug)?;
        let mut threads = self.load_threads(slug)?;
        let thread = threads
            .iter_mut()
            .find(|t| t.thread_id == thread_id && Self::thread_belongs_to_app(t, app))
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{thread_id}'")))?;
        thread.status = clean_status.to_string();
        thread.updated_at = Utc::now();
        let updated = thread.clone();
        self.persist_threads(slug, &threads)?;
        Ok(updated)
    }

    pub(crate) fn mark_seen(
        &self,
        app: &CmsAppRecord,
        slug: &str,
        thread_id: &str,
        viewer_role: ChatSenderRole,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<CmsChatThread, FabricError> {
        let mtx = self.site_lock(slug);
        let _guard = mtx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _peer = self.lock_site_chat(slug)?;
        let mut threads = self.load_threads(slug)?;
        let idx = threads
            .iter()
            .position(|t| t.thread_id == thread_id && Self::thread_belongs_to_app(t, app))
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{thread_id}'")))?;
        Self::authorize_thread_access(app, &threads[idx], visitor_secret, owner_tenant_id)?;
        if viewer_role == ChatSenderRole::Owner && owner_tenant_id != Some(app.tenant_id.as_str()) {
            return Err(FabricError::Unauthorized);
        }
        match viewer_role {
            ChatSenderRole::Owner => threads[idx].unread_owner_count = 0,
            ChatSenderRole::Visitor => threads[idx].unread_visitor_count = 0,
        }
        let updated = threads[idx].clone();
        self.persist_threads(slug, &threads)?;
        Ok(updated)
    }

    pub(crate) fn set_presence(&self, tenant_id: &str, app_id: &str, online: bool) {
        let now = Utc::now();
        self.presence
            .write()
            .insert(Self::presence_map_key(tenant_id, app_id), (online, now));
        if let Ok(bytes) = serde_json::to_vec(&(online, now)) {
            if let Some(ref coord) = self.coordinator {
                let _ = coord.set_bytes_sync(
                    &Self::presence_coord_key(tenant_id, app_id),
                    &bytes,
                    "galxai:cms_chat:invalidate",
                    format!("{tenant_id}:{app_id}").as_bytes(),
                );
            }
            let _ = self
                .r2
                .put_bytes_coherent(&Self::presence_r2_key(tenant_id, app_id), bytes);
        }
    }

    pub(crate) fn is_online(&self, tenant_id: &str, app_id: &str) -> bool {
        if let Some(ref coord) = self.coordinator {
            if let Ok(Some(bytes)) =
                coord.get_bytes_sync(&Self::presence_coord_key(tenant_id, app_id))
            {
                if let Ok((online, ts)) = serde_json::from_slice::<(bool, DateTime<Utc>)>(&bytes) {
                    return online && Utc::now() - ts <= Duration::seconds(60);
                }
            }
        }
        if self.r2.has_cloudflare() {
            if let Ok(bytes) = self
                .r2
                .get_bytes_fresh(&Self::presence_r2_key(tenant_id, app_id))
            {
                if let Ok((online, ts)) = serde_json::from_slice::<(bool, DateTime<Utc>)>(&bytes) {
                    return online && Utc::now() - ts <= Duration::seconds(60);
                }
            }
        }
        self.presence
            .read()
            .get(&Self::presence_map_key(tenant_id, app_id))
            .is_some_and(|(online, ts)| *online && Utc::now() - *ts <= Duration::seconds(60))
    }

    pub(crate) fn set_thread_tags(
        &self,
        app: &CmsAppRecord,
        slug: &str,
        thread_id: &str,
        tags: &[String],
    ) -> Result<CmsChatThread, FabricError> {
        let clean_tags = sanitize_chat_tags(tags);
        let mtx = self.site_lock(slug);
        let _guard = mtx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _peer = self.lock_site_chat(slug)?;
        let mut threads = self.load_threads(slug)?;
        let thread = threads
            .iter_mut()
            .find(|t| t.thread_id == thread_id && Self::thread_belongs_to_app(t, app))
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{thread_id}'")))?;
        thread.tags = clean_tags;
        thread.updated_at = Utc::now();
        let updated = thread.clone();
        self.persist_threads(slug, &threads)?;
        Ok(updated)
    }

    pub(crate) fn set_csat_rating(
        &self,
        app: &CmsAppRecord,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        rating: u8,
        comment: Option<&str>,
    ) -> Result<CmsChatThread, FabricError> {
        if !(1..=5).contains(&rating) {
            return Err(FabricError::BadRequest(
                "csat_rating must be between 1 and 5".to_string(),
            ));
        }
        let mtx = self.site_lock(slug);
        let _guard = mtx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _peer = self.lock_site_chat(slug)?;
        let mut threads = self.load_threads(slug)?;
        let idx = threads
            .iter()
            .position(|t| t.thread_id == thread_id && Self::thread_belongs_to_app(t, app))
            .ok_or_else(|| FabricError::ArtifactNotFound(format!("chat thread '{thread_id}'")))?;
        Self::authorize_thread_access(app, &threads[idx], visitor_secret, None)?;
        threads[idx].csat_rating = Some(rating);
        threads[idx].csat_comment = sanitize_chat_csat_comment(comment);
        let updated = threads[idx].clone();
        self.persist_threads(slug, &threads)?;
        Ok(updated)
    }

    pub(crate) fn delete_site_verified(
        &self,
        tenant_id: &str,
        app_id: &str,
        published_slug: Option<&str>,
    ) {
        self.presence
            .write()
            .remove(&Self::presence_map_key(tenant_id, app_id));
        let _ = self
            .r2
            .delete_bytes(&Self::presence_r2_key(tenant_id, app_id));
        let mut keys = vec![Self::presence_coord_key(tenant_id, app_id)];

        if let Some(slug) = published_slug.filter(|s| !s.trim().is_empty()) {
            let mtx = self.site_lock(slug);
            let _guard = mtx
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let threads = self.load_threads(slug).unwrap_or_default();
            let matching: Vec<CmsChatThread> = threads
                .into_iter()
                .filter(|t| {
                    t.app_id == app_id && t.tenant_id.as_deref().is_none_or(|tid| tid == tenant_id)
                })
                .collect();
            self.threads_cache.write().remove(slug);
            self.messages_cache
                .write()
                .retain(|k, _| !k.starts_with(&format!("{slug}:")));
            let _ = self.r2.delete_bytes(&Self::threads_r2_key(slug));
            keys.push(format!("galxai:cms_chat:threads:{slug}"));
            for t in &matching {
                let _ = self
                    .r2
                    .delete_bytes(&Self::messages_r2_key(slug, &t.thread_id));
                keys.push(format!("galxai:cms_chat:msgs:{slug}:{}", t.thread_id));
            }
        }
        if let Some(ref coord) = self.coordinator {
            let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
            let _ = coord.del_and_publish_sync(
                &key_refs,
                "galxai:cms_chat:invalidate",
                published_slug.unwrap_or(app_id).as_bytes(),
            );
        }
    }
}
