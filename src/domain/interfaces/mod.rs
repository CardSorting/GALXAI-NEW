// [LAYER: DOMAIN]
//! Formal Contractual Sovereignty traits for infrastructure adapters.
//! Following HEAV3NS-JOY conventions: Every infrastructure capability consumed by Core
//! is bound to a formal `I<ClassName>` contract in `src/domain/interfaces/`.

mod cms_ops_bridge;
mod cms_themes;
mod isolation;
pub use cms_ops_bridge::ICmsOpsBridge;
pub use cms_themes::{ICmsThemeRegistry, ThemeEventKind};
pub use isolation::IIsolationRegistry;

use chrono::{DateTime, Utc};

use crate::domain::cms::{
    CmsAppFile, CmsAppRecord, CmsPageOverlay, CmsSyndicationFeed, CreateCmsAppRequest,
    MicroUpdateRequest, PublishCmsRequest, SiteThemeBinding,
};
use crate::domain::types::{
    EncryptedCredential, ExecutionRun, FabricError, ProviderKind, ResultManifest, Shard,
    WorkloadPool,
};

/// Formal contract for tenant credential encryption and key derivation.
pub trait ICredentialVault {
    fn encrypt_credential(
        &self,
        tenant_id: &str,
        shard_id: &str,
        revision: u32,
        plaintext_api_key: &str,
    ) -> Result<EncryptedCredential, FabricError>;
    fn decrypt_credential(
        &self,
        tenant_id: &str,
        shard_id: &str,
        cred: &EncryptedCredential,
    ) -> Result<String, FabricError>;
}

/// Formal contract for D1 system of record, run lifecycle, and transactional outbox.
pub trait ID1Ledger {
    fn register_tenant_token(&self, tenant_id: &str, token: &str);
    fn authenticate_token(&self, token: &str) -> Result<String, FabricError>;
    fn upsert_shard(&self, shard: Shard) -> Result<(), FabricError>;
    fn get_shard_for_tenant(&self, tenant_id: &str, shard_id: &str) -> Result<Shard, FabricError>;
    fn list_shards_for_tenant(&self, tenant_id: &str) -> Vec<Shard>;
    fn upsert_pool(&self, pool: WorkloadPool) -> Result<(), FabricError>;
    fn get_pool_for_tenant(
        &self,
        tenant_id: &str,
        pool_id: &str,
    ) -> Result<WorkloadPool, FabricError>;
    fn list_pools_for_tenant(&self, tenant_id: &str) -> Vec<WorkloadPool>;
    fn get_run_for_tenant(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError>;
    fn list_runs_for_tenant(&self, tenant_id: &str) -> Vec<ExecutionRun>;
}

/// Formal contract for R2 immutable object storage, event segments, CAS deduplication, and ResultManifest durability.
pub trait IR2ObjectStore {
    fn put_bytes(&self, key: &str, data: Vec<u8>);
    fn put_if_absent(&self, key: &str, data: Vec<u8>) -> bool;
    fn get_bytes(&self, key: &str) -> Result<Vec<u8>, FabricError>;
    fn load_manifest(&self, tenant_id: &str, run_id: &str) -> Result<ResultManifest, FabricError>;
    fn put_cas_blob(&self, tenant_id: &str, data: Vec<u8>) -> (String, String);
    fn get_cas_blob(&self, tenant_id: &str, expected_hash: &str) -> Result<Vec<u8>, FabricError>;
    fn cas_blob_exists(&self, tenant_id: &str, hash_hex: &str) -> bool;
    fn is_cas_blob_referenced(&self, tenant_id: &str, hash_hex: &str) -> bool;
    fn delete_cas_blob(&self, tenant_id: &str, hash_hex: &str) -> Result<bool, FabricError>;
    fn garbage_collect_cas_blobs(&self, tenant_id: &str) -> Result<Vec<String>, FabricError>;
}

/// Callback invoked incrementally as UTF-8 text deltas arrive from an upstream SSE stream.
pub type TextDeltaCallback = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// Formal contract for inference provider requests.
pub trait IProviderRequest {
    fn model_name(&self) -> &str;
    fn is_streaming(&self) -> bool;
}

/// Formal contract for provider adapter dispatch and fault simulation.
pub trait IProviderAdapterRegistry {
    fn clear_faults(&self);
}

/// Formal contract for tenant BYOK shard access and availability.
pub trait IShard {
    fn shard_id(&self) -> &str;
    fn tenant_id(&self) -> &str;
    fn provider(&self) -> ProviderKind;
    fn max_concurrency(&self) -> usize;
    fn is_available_at(&self, now: DateTime<Utc>) -> bool;
    fn has_capacity(&self) -> bool;
}

impl IShard for Shard {
    fn shard_id(&self) -> &str {
        &self.shard_id
    }
    fn tenant_id(&self) -> &str {
        &self.tenant_id
    }
    fn provider(&self) -> ProviderKind {
        self.provider
    }
    fn max_concurrency(&self) -> usize {
        self.max_concurrency
    }
    fn is_available_at(&self, now: DateTime<Utc>) -> bool {
        Shard::is_available_at(self, now)
    }
    fn has_capacity(&self) -> bool {
        Shard::has_capacity(self)
    }
}

/// Formal contract for the multi-tenant HEAV3NS-PRESS + HEAV3NS-MICRO CMS bridge.
pub trait ICmsBridge: Send + Sync {
    fn create_app(
        &self,
        tenant_id: &str,
        req: CreateCmsAppRequest,
    ) -> Result<CmsAppRecord, FabricError>;

    fn get_app(&self, tenant_id: &str, app_id: &str) -> Result<CmsAppRecord, FabricError>;

    fn list_apps(&self, tenant_id: &str) -> Vec<CmsAppRecord>;

    fn apply_micro_update(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: MicroUpdateRequest,
    ) -> Result<CmsAppRecord, FabricError>;

    fn publish_to_press(
        &self,
        tenant_id: &str,
        app_id: &str,
        req: PublishCmsRequest,
    ) -> Result<CmsAppRecord, FabricError>;

    fn unpublish_from_press(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<CmsAppRecord, FabricError>;

    fn delete_app(&self, tenant_id: &str, app_id: &str) -> Result<(), FabricError>;

    fn commit_theme_mutation(
        &self,
        tenant_id: &str,
        app_id: &str,
        binding: SiteThemeBinding,
        updated_files: Vec<CmsAppFile>,
        appended_pages: Vec<CmsPageOverlay>,
    ) -> Result<CmsAppRecord, FabricError>;

    fn get_published_by_slug(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsAppRecord, FabricError>;

    fn resolve_site_by_host(
        &self,
        host: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsAppRecord, FabricError>;

    fn get_syndication_feed(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<CmsSyndicationFeed, FabricError>;

    fn record_site_visit(
        &self,
        slug: &str,
        page_slug: &str,
        visitor_fingerprint: &str,
        referrer: Option<&str>,
        channel: Option<&str>,
        viewer_tenant_id: Option<&str>,
    ) -> Result<(), FabricError>;

    fn record_bio_link_click(
        &self,
        slug: &str,
        link_id: &str,
        visitor_fingerprint: &str,
        channel: Option<&str>,
        viewer_tenant_id: Option<&str>,
    ) -> Result<String, FabricError>;

    fn get_site_analytics(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<crate::domain::types::CmsSiteAnalytics, FabricError>;

    fn get_site_analytics_by_slug(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<crate::domain::types::CmsSiteAnalytics, FabricError>;

    fn post_chat_message(
        &self,
        input: crate::domain::types::PostChatMessageInput<'_>,
    ) -> Result<crate::domain::types::PostChatOutcome, FabricError>;

    fn get_chat_thread(
        &self,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<
        (
            crate::domain::types::CmsChatThread,
            Vec<crate::domain::types::CmsChatMessage>,
        ),
        FabricError,
    >;

    fn list_owner_chat_threads(
        &self,
        tenant_id: &str,
        app_id: &str,
    ) -> Result<Vec<crate::domain::types::CmsChatThread>, FabricError>;

    fn set_chat_thread_status(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
        status: &str,
    ) -> Result<crate::domain::types::CmsChatThread, FabricError>;

    fn set_chat_thread_tags(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
        tags: &[String],
    ) -> Result<crate::domain::types::CmsChatThread, FabricError>;

    fn suggest_owner_chat_reply(
        &self,
        tenant_id: &str,
        app_id: &str,
        thread_id: &str,
    ) -> Result<(String, Vec<String>), FabricError>;

    fn mark_chat_thread_seen(
        &self,
        slug: &str,
        thread_id: &str,
        viewer_role: crate::domain::types::ChatSenderRole,
        visitor_secret: Option<&str>,
        owner_tenant_id: Option<&str>,
    ) -> Result<crate::domain::types::CmsChatThread, FabricError>;

    fn set_owner_chat_presence(
        &self,
        tenant_id: &str,
        app_id: &str,
        online: bool,
    ) -> Result<(), FabricError>;

    fn get_owner_chat_presence(
        &self,
        slug: &str,
        viewer_tenant_id: Option<&str>,
    ) -> Result<bool, FabricError>;

    fn rate_chat_thread(
        &self,
        slug: &str,
        thread_id: &str,
        visitor_secret: Option<&str>,
        rating: u8,
        comment: Option<&str>,
        viewer_tenant_id: Option<&str>,
    ) -> Result<crate::domain::types::CmsChatThread, FabricError>;

    /// Starts optional cross-replica cache invalidation listener (`PSUBSCRIBE`), returning `true`
    /// if distributed Pub/Sub invalidation is enabled.
    fn start_coherence_subscriber(&self) -> bool {
        false
    }
}
