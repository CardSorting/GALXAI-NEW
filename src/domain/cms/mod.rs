// [LAYER: DOMAIN]
//! Multi-tenant CMS domain module uniting HEAV3NS-PRESS core immutability,
//! HEAV3NS-MICRO page overlays, and React + TypeScript client bundles.

pub mod analytics;
pub mod app;
pub mod commands;
pub mod models;
pub mod policy;
pub mod runtime;

pub use analytics::{
    extract_bio_links_from_pages, extract_bio_profile, normalize_share_channel,
    sanitize_external_url, BioLinkRef, CmsSiteAnalytics, DailyVisitBucket,
};
pub use app::{CmsAppRecord, CmsPublishRecord, CmsSyndicationFeed};
pub use commands::{CreateCmsAppRequest, MicroUpdateRequest, PublishCmsRequest};
pub use models::{CmsPageOverlay, CmsPublishTarget, CmsVisibility};
pub use policy::{
    allocate_unique_slug, build_app_domain, build_app_url, build_immutable_press_manifest_file,
    extract_subdomain_from_host, validate_cms_slug, validate_custom_domain, validate_micro_files,
    validate_tenant_ownership, PARENT_CMS_DOMAIN, PRESS_RUNTIME_PATH,
};
pub use runtime::{CmsAppFile, CmsFileLayer, PressRuntimeManifest};
